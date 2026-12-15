<?php
const A = false && NEVER_DEFINED;
const B = true || ALSO_MISSING;
const C = true ? 7 : MISSING_BRANCH;
const D = 5 ?? MISSING_COALESCE;
var_dump(A, B, C, D);
