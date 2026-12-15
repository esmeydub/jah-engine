<?php
function install() { try { return 7; } finally { define('FINAL_VALUE', 9); } }
echo install(), '|', FINAL_VALUE, "\n";
