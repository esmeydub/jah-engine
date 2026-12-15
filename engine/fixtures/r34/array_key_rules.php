<?php
const DATA = ['2' => 'a', 2 => 'b', true => 'c', null => 'd'];
echo count(DATA), '|', DATA[2], DATA[1], DATA[''], "\n";
