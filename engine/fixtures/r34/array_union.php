<?php
const LEFT_SIDE = [1 => 10, 2 => 20];
const JOINED = LEFT_SIDE + [2 => 99, 3 => 30];
echo count(JOINED), '|', JOINED[1], '|', JOINED[2], '|', JOINED[3], "\n";
