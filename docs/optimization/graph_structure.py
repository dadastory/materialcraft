"""Replay former graph count cutoffs through the shipping CLI and verify saved SBS topology."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import subprocess
import time
import xml.etree.ElementTree as ET

from replay import BUILD_NAMES, release_cli


def generate(work):
    package = '<package><content>'
    close = '</content></package>'
    def graph(name):
        return f'<graph><identifier v="{name}"/>'
    def uniform(uid):
        return (f'<compNode><uid v="{uid}"/><compOutputs><compOutput><uid v="{uid + 10000000}"/></compOutput></compOutputs>'
                '<compImplementation><compFilter><filter v="uniform"/></compFilter></compImplementation></compNode>')
    with (work / 'nodes.sbs').open('w') as out:
        out.write(package + graph('Wide') + '<compNodes>')
        out.writelines(uniform(i) for i in range(1, 100_002))
        out.write('</compNodes></graph>' + close)
    with (work / 'graphs.sbs').open('w') as out:
        out.write(package)
        out.writelines(graph(f'Graph{i}') + '<compNodes/></graph>' for i in range(4097))
        out.write(close)
    with (work / 'wires.sbs').open('w') as out:
        out.write(package + graph('Empty') + '<compNodes/></graph>' + graph('Wires') + '<compNodes>' + uniform(1))
        inputs = ''.join(f'<connection><identifier v="input:{i}"/><connRef v="1"/></connection>' for i in range(100))
        for i in range(10_001):
            out.write(f'<compNode><uid v="{i+2}"/><connections>')
            out.write(inputs if i < 10_000 else '<connection><identifier v="input:0"/><connRef v="1"/></connection>')
            out.write('</connections><compImplementation><compFilter><filter v="pixelprocessor"/></compFilter></compImplementation></compNode>')
        out.write('</compNodes></graph>' + close)
    with (work / 'interfaces.sbs').open('w') as out:
        out.write(package + graph('Empty') + '<compNodes/></graph>' + graph('Source') + '<paraminputs>')
        for i in range(1000):
            out.write(f'<paraminput><identifier v="p{i}"/><uid v="{2000000+i}"/><type v="1"/></paraminput>')
        out.write('</paraminputs><compNodes>')
        for i in range(1000):
            out.write(f'<compNode><uid v="{3000000+i}"/><compImplementation><compInputBridge><entry v="{2000000+i}"/></compInputBridge></compImplementation></compNode>')
        out.write('</compNodes></graph>' + graph('Wires') + '<compNodes>' + uniform(1))
        connections = [f'<connection><identifier v="p{i}"/><connRef v="1"/></connection>' for i in range(1000)]
        inputs = ''.join(connections)
        for i in range(1001):
            out.write(f'<compNode><uid v="{i+2}"/><connections>')
            out.write(inputs if i < 1000 else connections[0])
            out.write('</connections><compImplementation><compInstance><path v="pkg:///Source"/><materialcraftInterface/></compInstance></compImplementation></compNode>')
        out.write('</compNodes></graph>' + close)

    with (work / 'placeholders.sbs').open('w') as out:
        out.write(package + graph('Ports') + '<compNodes><compNode><uid v="1"/><compOutputs>')
        for port in range(1, 97):
            out.write(f'<compOutput><uid v="{port+100}"/><comptype v="2"/></compOutput>')
        operation = '<compImplementation><compFilter><filter v="future_filter"/></compFilter></compImplementation>'
        out.write('</compOutputs>' + operation + '</compNode><compNode><uid v="2"/><connections>')
        for port in range(1, 97):
            out.write(f'<connection><identifier v="source_{port}"/><connRef v="1"/><connRefOutput v="{port+100}"/></connection>')
        out.write('</connections>' + operation + '</compNode></compNodes></graph>' + close)

    with (work / 'nested.sbs').open('w') as out:
        out.write(package)
        for i in range(97):
            name = 'Leaf' if i == 0 else f'Layer{i}'
            out.write(graph(name) + '<graphOutputs><graphoutput><identifier v="basecolor"/><uid v="20"/><channels v="1"/>'
                      '<usages><usage><name v="basecolor"/></usage></usages></graphoutput></graphOutputs><compNodes>')
            if i == 0:
                out.write(uniform(1))
            else:
                child = 'Leaf' if i == 1 else f'Layer{i-1}'
                out.write(f'<compNode><uid v="1"/><compOutputs><compOutput><uid v="10000001"/><comptype v="1"/></compOutput></compOutputs>'
                          f'<compImplementation><compInstance><path v="pkg:///{child}"/><outputBridgings><outputBridging><uid v="10000001"/>'
                          '<identifier v="basecolor"/></outputBridging></outputBridgings></compInstance></compImplementation></compNode>')
            out.write('<compNode><uid v="2"/><connections><connection><identifier v="inputNodeOutput"/><connRef v="1"/>'
                      '<connRefOutput v="10000001"/></connection></connections><compImplementation><compOutputBridge><output v="20"/>'
                      '</compOutputBridge></compImplementation></compNode></compNodes></graph>')
        out.write(close)


def inspect_xml(path):
    counts = dict(graph=0, compNode=0, connection=0)
    stack = []
    topology = hashlib.sha256()
    for event, element in ET.iterparse(path, events=('start', 'end')):
        if event == 'start':
            stack.append(element)
            if element.tag == 'graph':
                uids = {}
                output_slots = {}
                ordinal = 0
            elif element.tag == 'compNode':
                ordinal += 1
                output_count = 0
            elif element.tag == 'compOutput':
                output_count += 1
            elif element.tag == 'connection':
                source, source_port, port = None, None, ''
        else:
            if element.tag in counts:
                counts[element.tag] += 1
            parent = stack[-2].tag if len(stack) > 1 else ''
            if element.tag == 'uid' and parent == 'compNode':
                uids[element.get('v')] = ordinal
            elif element.tag == 'uid' and parent == 'compOutput':
                output_slots[ordinal, element.get('v')] = output_count
            elif parent == 'connection' and element.tag == 'connRef':
                source = uids[element.get('v')]
            elif parent == 'connection' and element.tag == 'connRefOutput':
                source_port = element.get('v')
            elif parent == 'connection' and element.tag == 'identifier':
                port = element.get('v')
                if port == 'input:0':
                    port = 'input'
            elif element.tag == 'connection':
                slot = output_slots[source, source_port] if source_port else 1
                topology.update(f"{counts['graph']} {source} {slot} {ordinal} {port}\n".encode())
            stack.pop()
            if stack:
                stack[-1].remove(element)
    counts['wire_sha256'] = topology.hexdigest()
    return counts


def nested(cli, work, env, baseline):
    project = work / 'nested.sbs'
    material = work / 'nested.mcmat'
    for name, args in [('leaf', ['export', project, work/'leaf', '--graph', 'Leaf', '--size', '16']),
                       ('nested', ['export', project, work/'nested', '--graph', 'Layer96', '--size', '16']),
                       ('publish', ['publish', project, material, '--graph', 'Layer96']),
                       ('portable', ['export', material, work/'portable', '--size', '16'])]:
        if name == 'portable' and not material.is_file():
            continue
        result = subprocess.run([cli, *args], capture_output=True, text=True, env=env)
        record = {'case': name, 'exit': result.returncode}
        if result.returncode:
            record['error'] = result.stderr.strip().splitlines()[-1]
        elif name != 'publish':
            png, = (work/name).glob('*.png')
            record['png_sha256'] = hashlib.sha256(png.read_bytes()).hexdigest()
            if name == 'leaf':
                leaf = record['png_sha256']
            elif not baseline:
                assert record['png_sha256'] == leaf, record
        print(json.dumps(record), flush=True)
        if not baseline:
            assert result.returncode == 0, record


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('build', choices=BUILD_NAMES)
    parser.add_argument('work', type=Path)
    parser.add_argument('--baseline', action='store_true', help='record the older results, including missing nodes and wires')
    parser.add_argument('--generate', action='store_true')
    parser.add_argument('--case', choices=('graphs', 'nodes', 'wires', 'interfaces', 'placeholders', 'nested'), action='append')
    args = parser.parse_args()
    cli = release_cli(original=args.build == "original", candidate=args.build == "candidate")
    work = args.work.resolve()
    work.mkdir(parents=True, exist_ok=True)
    if args.generate:
        generate(work)
    with cli.open('rb') as executable:
        print(json.dumps({'cli_sha256': hashlib.file_digest(executable, 'sha256').hexdigest()}), flush=True)
    env = {**os.environ, 'MATERIALCRAFT_NO_PREFS': '1', 'MATERIALCRAFT_COMPUTE': 'cpu'}
    for filename, command, params in [('graphs', 'graph.open', {'graph': 4096}), ('nodes', 'graph.select', {'ids': [100001]}),
                                      ('wires', 'graph.open', {'graph': 0}), ('interfaces', 'graph.open', {'graph': 0}),
                                      ('placeholders', 'graph.open', {'graph': 0})]:
        if args.case and filename not in args.case:
            continue
        output = work / f'{filename}-saved.sbs'
        start = time.monotonic()
        try:
            result = subprocess.run([cli, 'run', work / f'{filename}.sbs', command, json.dumps(params), '-o', output],
                                capture_output=True, text=True, env=env, timeout=90 if args.baseline and filename == 'interfaces' else None)
        except subprocess.TimeoutExpired:
            print(json.dumps({'case': filename, 'completed': False, 'timeout_seconds': 90}), flush=True)
            continue
        record = {'case': filename, 'exit': result.returncode, 'command_seconds': round(time.monotonic() - start, 3)}
        if result.returncode:
            record['error'] = result.stderr.strip().splitlines()[-1] if result.stderr.strip() else str(result.returncode)
        else:
            record['saved'] = inspect_xml(output)
            if not args.baseline:
                assert record['saved'] == inspect_xml(work / f'{filename}.sbs'), record
                reopened = subprocess.run([cli, 'run', output, command, json.dumps(params)], capture_output=True, text=True, env=env)
                assert reopened.returncode == 0, reopened.stderr
                record['reopened'] = True
        print(json.dumps(record), flush=True)
        if not args.baseline:
            assert result.returncode == 0, record
    if not args.case or 'nested' in args.case:
        nested(cli, work, env, args.baseline)


if __name__ == '__main__':
    main()
