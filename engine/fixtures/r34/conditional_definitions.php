<?php
if (false) { define('SKIPPED', 1); }
if (true) { define('CHOSEN', 8); }
var_dump(defined('SKIPPED'), defined('CHOSEN'));
echo CHOSEN, "\n";
