#!/usr/bin/env python3
"""Supported PHP strings: check byte-exact stdout and typed returns in both modes."""
import json, subprocess, sys
from pathlib import Path
out,rust,php,fixtures=map(Path,sys.argv[1:5]); oracle='--oracle-only' in sys.argv[5:]
work=out/'string-literals';work.mkdir()
def record(data):
    return b'string:'+str(len(data)).encode()+b':'+data.hex().encode()+b'\n'
# Independent expected bytes; raw literals keep PHP escapes intact.
literals={
    'plain': (br'"hello"',b'hello'),
    'empty': (br'""',b''),
    'controls': (br'"\n\r\t\v\e\f"',b'\n\r\t\x0b\x1b\x0c'),
    'quote_slash_dollar': (br'"\"\\\$"',b'"\\$'),
    'octal_width': (br'"\0\07\101\377\1234"',b'\0\x07A\xffS4'),
    'hex_width': (br'"\x0\x41\Xff\x414\xaZ"',b'\0A\xffA4\x0aZ'),
    'unknown': (br'"\q\xG\8\uQ\U{41}\a\b"',br'\q\xG\8\uQ\U{41}\a\b'),
    'unicode_widths': (br'"\u{0}\u{7f}\u{80}\u{7ff}\u{800}\u{ffff}\u{10000}\u{10ffff}"',b'\x00\x7f\xc2\x80\xdf\xbf\xe0\xa0\x80\xef\xbf\xbf\xf0\x90\x80\x80\xf4\x8f\xbf\xbf'),
    'unicode_surrogates': (br'"\u{D800}\u{DFFF}"',b'\xed\xa0\x80\xed\xbf\xbf'),
    'unicode_zeros': (br'"\u{0000000000000041}"',b'A'),
    'raw_binary': (b'"\x00\xff\xc0"',b'\x00\xff\xc0'),
    'raw_multiline': (b'"a\nb\r\nc"',b'a\nb\r\nc'),
    'dollar_non_identifier': (br'"$5 $! $"',b'$5 $! $'),
    'escaped_interpolation': (br'"\$var {\$x}"',b'$var {$x}'),
    'encoded_dollar': (br'"\x24name\u{24}other"',b'$name$other'),
    'prefix_lower': (br'b"\x41"',b'A'),
    'prefix_upper': (br'B"\101"',b'A'),
    'single_prefix': (br"b'\n'",br'\n'),
    'single_prefix_upper': (br"B'\x41'",br'\x41'),
    'single_preservation': (br"'\n\x41\$x'",br'\n\x41\$x'),
    'single_quote_slash': (br"'\'\\'",b"'\\"),
    'double_single_quote': (br'''"\'"''',b"\\'"),
    'tag_comment_bytes': (br'"?> /* // # <?php"',b'?> /* // # <?php'),
    'slash_newline': (b'"a\\\nb"',b'a\\\nb'),
}
cases={name:(b'<?php return '+src+b';',record(expected),b'') for name,(src,expected) in literals.items()}
cases.update({
 'defaults': (br'<?php function f($s="\x41",$t=b"\0"){return $s.$t;}return f();',record(b'A\0'),b''),
 'forward_default': (br'<?php return f();function f($x="\u{20ac}"){return $x;}',record(b'\xe2\x82\xac'),b''),
 'binary_key': (br'<?php $a=["\0\xff"=>7];return $a["\x00\377"];',b'integer:7\n',b''),
 'numeric_key': (br'<?php $a=["\x31"=>7];return $a[1];',b'integer:7\n',b''),
 'strict': (br'''<?php return "\x41"==='A';''',b'boolean:1\n',b''),
 'cow': (br'<?php $a="\0A";$b=$a;$b.="\xff";echo $a;return $b;',record(b'\0A\xff'),b'\0A'),
 'echo_binary': (br'<?php echo "\0\xff\n";return "ok";',record(b'ok'),b'\0\xff\n'),
 'match': (br'''<?php return match("\x41"){'A'=>7,default=>0};''',b'integer:7\n',b''),
 'truth': (br'<?php return empty("\x30")&&!empty("\0");',b'boolean:1\n',b''),
 'simple_interpolation': (br'<?php $x="A\0";$n=-13;return "<$x,{$n}x,\$n>";',record(b'<A\0,-13x,$n>'),b''),
 'literal_offset_interpolation': (br'<?php $a=[0=>"A\0","-0"=>"B","0x0"=>"C","name"=>"D"];return "<$a[0],$a[-0],$a[0x0],$a[name]>";',record(b'<A\0,B,C,D>'),b''),
 'coalesce': (br'<?php $a=[];$a["\x41"]??="\0";return $a["A"];',record(b'\0'),b''),
})
negative={
 'interpolation':br'<?php $x=[1];return "$x[$index]";',
 'braced':br'<?php return "{$x[0]}";',
 'deprecated_braced':br'<?php return "${x}";',
 'unicode_identifier':b'<?php return "$\xc3\xa9";',
 'even_slashes':br'<?php return "\\$x[$index]";',
 'unreachable':br'<?php return 1;echo "$x[$index]";',
 'prefix_interpolation':br'<?php return b"$obj->x";',
 'default_interpolation':br'<?php function f($x="$y"){}',
 'unterminated':br'<?php return "abc;',
 'escaped_end':br'<?php return "abc\";',
 'unicode_empty':br'<?php return "\u{}";',
 'unicode_bad_digit':br'<?php return "\u{G}";',
 'unicode_unclosed':br'<?php return "\u{41";',
 'unicode_overflow':br'<?php return "\u{110000}";',
 'unicode_huge':br'<?php return "\u{FFFFFFFFFFFFFFFFFFFFFFFF}";',
 'octal_overflow_warning':br'<?php return "\400";',
 'heredoc':b'<?php return <<<E\nhello\nE;',
 'nowdoc':b"<?php return <<<'E'\nhello\nE;",
}
rows=[]
for name,(src,expected,stdout) in cases.items():
    path=work/(name+'.php');path.write_bytes(src)
    a=subprocess.run([str(php),'-n',str(fixtures/'array_source_reference.php'),str(path.resolve())],capture_output=True,timeout=30)
    if a.returncode or a.stdout!=stdout or a.stderr!=expected:raise RuntimeError((name,a.returncode,a.stdout,a.stderr,stdout,expected))
    if oracle:print('ORACLE',name,'PASS');continue
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust),'--inspect-return']+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        row=dict(case=name,mode=mode,php_exit=a.returncode,rust_exit=b.returncode,php_return=a.stderr.hex(),rust_return=b.stderr.hex(),php_stdout=a.stdout.hex(),rust_stdout=b.stdout.hex());rows.append(row)
        (out/'string-literals-differential.json').write_text(json.dumps(rows,indent=2)+'\n')
        if b.returncode or b.stdout!=stdout or b.stderr!=expected:raise RuntimeError(row)
    print('STRING_LITERAL',name,'PASS (both modes)',flush=True)
if oracle:print('ORACLE_CASES:',len(cases));sys.exit(0)
for name,src in negative.items():
    path=work/('reject-'+name+'.php');path.write_bytes(src)
    for mode in ('contiguous','segmented'):
        b=subprocess.run([str(rust)]+(['--segmented-arrays'] if mode=='segmented' else [])+[str(path.resolve())],capture_output=True,timeout=30)
        if b.returncode!=1 or b.stdout or b'compile error' not in b.stderr:raise RuntimeError((name,mode,b.returncode,b.stdout,b.stderr))
        (work/('reject-'+name+'-'+mode+'.stderr')).write_bytes(b.stderr)
    print('STRING_LITERAL_REJECTION',name,'PASS (both modes)',flush=True)
print('STRING_LITERAL_DIFFERENTIAL_EXECUTIONS:',len(rows))
print('STRING_LITERAL_REJECTION_EXECUTIONS:',2*len(negative))
print('NATIVE_STRING_LITERALS: PASS')
