<?php
$f=function($x='abc'){$x=$x.'!';return $x;}; echo $f(), '|', $f(), '|', $f('q');
