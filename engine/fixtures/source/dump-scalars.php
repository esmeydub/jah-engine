<?php
$number = -9223372036854775807 - 1;
$result = VAR_DUMP(null, true, false, $number, 0.1, -0.0, 1e-5, 1e-4, 1e16, 1e17, 5e-324, "A\0B",);
return $result;
