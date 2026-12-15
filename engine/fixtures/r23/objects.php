<?php
class SourceSpelling {}
class LeafSpelling extends SourceSpelling {}
$leaf = new LeafSpelling();
$alias =& $leaf;
$name = get_debug_type($alias);
$name[0] = 'x';
echo $name, '|', get_debug_type($leaf), '|', gettype($leaf), '|', get_debug_type(new stdClass), '|', get_debug_type(new ValueError), "\n";
var_dump(is_object($leaf), is_scalar($leaf), is_numeric($leaf));
