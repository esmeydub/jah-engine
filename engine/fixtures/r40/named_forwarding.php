<?php
function combine($left, $right, $suffix) {
    echo $left;
    echo $right;
    echo $suffix;
}
call_user_func_array('combine', ['right' => 'B', 'suffix' => 'C', 'left' => 'A']);
call_user_func_array('combine', [17 => '1', 'right' => '2', 'suffix' => '3']);
