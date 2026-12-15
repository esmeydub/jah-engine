"""Run the exact same source bytes in Rust and PHP reference, compare stdout and typed return."""
import json, subprocess, sys, random
from pathlib import Path
out, rust, php, fixtures = map(Path, sys.argv[1:5])
work = out / 'source-cases'; work.mkdir()
records = []
paths = sorted((fixtures/'source').glob('*.php'))
assert len(paths) == 20
rng = random.Random(807)
for i in range(16):
    n, m, k = rng.randrange(1, 120), rng.randrange(2, 10), rng.randrange(1, 15)
    p = work/f'generated-{i:02}.php'
    p.write_text(f'<?php\n$i=0; $s=0; while($i < {n}) {{ if ($i % {m} === 0) {{ $s=$s+$i*{k}; }} else {{ $s=$s-1; }} $i=$i+1; }} echo $s; return $s;\n')
    paths.append(p)
for p in paths:
    php_flags = ['-n', '-d', 'short_open_tag=0'] if p.name.startswith('tags-') else ['-n']
    a = subprocess.run([str(php), *php_flags, str(fixtures/'source_reference.php'), str(p.resolve())],
                       capture_output=True, timeout=20)
    modes = ('contiguous', 'segmented') if p.name.startswith(('print-', 'tags-', 'dump-', 'strlen-')) else ('contiguous',)
    for mode in modes:
        cmd = [str(rust), '--inspect-return']
        if mode == 'segmented':
            cmd.append('--segmented-arrays')
        b = subprocess.run([*cmd, str(p.resolve())], capture_output=True, timeout=20)
        record = dict(case=p.name, mode=mode, php_exit=a.returncode, rust_exit=b.returncode,
                      php_stdout=a.stdout.hex(), rust_stdout=b.stdout.hex(),
                      php_return=a.stderr.hex(), rust_return=b.stderr.hex())
        records.append(record)
        (out / 'source-differential.json').write_text(json.dumps(records, indent=2) + '\n')
        if a.returncode or b.returncode or a.stdout != b.stdout or a.stderr != b.stderr:
            raise RuntimeError(f'differential failed {p.name} ({mode}): {record}')
    print(f'SOURCE {p.name}: PASS', flush=True)
assert len(paths) == 36
assert len(records) == 48
negative = {'unsupported':b'<?php echo "$x[$index]";', 'syntax':b'<?php if(true){', 'undefined':b'<?php return $missing;', 'division':b'<?php echo 1/0;', 'unreachable_syntax':b'<?php return 1; if(true){function f(){}}', 'output_limit':b"<?php $i=0;while($i<20000){echo '"+b'x'*64+b"';$i=$i+1;}", 'fuel':b'<?php while(true){}'}
for name, source in negative.items():
    p=work/f'reject-{name}.php';p.write_bytes(source)
    b=subprocess.run([str(rust),str(p)],capture_output=True,timeout=30)
    expected_output = b'x' * 1_048_576 if name == 'output_limit' else b''
    if b.returncode != 1 or b.stdout != expected_output or not b.stderr:
        raise RuntimeError(f'expected rejection {name}: {b.returncode} {b.stdout[:100]!r} {b.stderr[:200]!r}')
    if name == 'output_limit' and b.stderr != b'execution error: Data(LimitExceeded)\n':
        raise RuntimeError((name, b.stderr))
    (work/f'reject-{name}.stderr').write_bytes(b.stderr)
    print(f'SOURCE_REJECTION {name}: PASS',flush=True)
print('SOURCE_DIFFERENTIAL_CASES: 36')
print('SOURCE_DIFFERENTIAL_EXECUTIONS: 48')
print('SOURCE_REJECTION_CASES: 7')
runtime_output = {
    'numeric-division': (b"<?php echo 7;$x=1/0;echo 8;", b"7"),
    'nested-binary-division': (b"<?php function f(){echo \"B\\0\";$x=1/0;}echo 'A';f();echo 'after';", b"AB\0"),
}
error_records = []
for name, (source, expected) in runtime_output.items():
    p = work / (name + '.php')
    p.write_bytes(source)
    official = subprocess.run(
        [str(php), '-n', '-d', 'display_errors=stderr', '-d', 'log_errors=0', str(p.resolve())],
        capture_output=True, timeout=30,
    )
    if official.returncode != 255 or official.stdout != expected or b'DivisionByZeroError' not in official.stderr:
        raise RuntimeError((name, official.returncode, official.stdout, official.stderr))
    for mode in ('contiguous', 'segmented'):
        cmd = [str(rust), '--inspect-return']
        if mode == 'segmented':
            cmd.append('--segmented-arrays')
        candidate = subprocess.run([*cmd, str(p.resolve())], capture_output=True, timeout=30)
        error_records.append(dict(
            case=name, mode=mode, php_exit=official.returncode, rust_exit=candidate.returncode,
            php_stdout=official.stdout.hex(), rust_stdout=candidate.stdout.hex(),
            php_stderr=official.stderr.hex(), rust_stderr=candidate.stderr.hex(),
        ))
        (out / 'source-error-output-differential.json').write_text(json.dumps(error_records, indent=2) + '\n')
        if candidate.returncode != 1 or candidate.stdout != expected or candidate.stderr != b'execution error: DivisionByZero\n':
            raise RuntimeError((name, mode, candidate.returncode, candidate.stdout, candidate.stderr))
    print(f'SOURCE_ERROR_OUTPUT {name}: PASS (both modes)', flush=True)
print('SOURCE_ERROR_OUTPUT_DIFFERENTIAL_EXECUTIONS: 4')
print('NATIVE_SOURCE_EXECUTION: PASS')
