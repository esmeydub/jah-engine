<?php
const A = 2 + 3 * 4;
const B = (A << 1) | 1;
const C = 'value=' . (B - 1);
const D = null ?? (A > 10 ? 'yes' : 'no');
echo A, '|', B, '|', C, '|', D, "\n";
