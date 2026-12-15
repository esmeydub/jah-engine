<?php
function parameter_pressure($iterations) {
    $completed = 0;
    while ($completed < $iterations) {
        $garbage = new stdClass;
        $garbage->self = $garbage;
        $completed = $completed + 1;
    }
    return $completed;
}

interface ParameterLeft {}
interface ParameterRight {}
class ParameterItem implements ParameterLeft, ParameterRight {
    public $n = 8;
    public $during = 0;
    public $same = false;
}
class ParameterKeeper {
    static function keep(ParameterLeft&ParameterRight $item): ParameterItem {
        $item->during = parameter_pressure(70000);
        return $item;
    }
}

function make_parameter_kept() {
    $item = new ParameterItem;
    $result = ParameterKeeper::keep($item);
    $result->same = $result === $item;
    unset($item);
    return $result;
}

$kept = make_parameter_kept();
$after = parameter_pressure(70000);
echo $kept->n, "\n";
return [$kept->during, $after, $kept->same, $kept->n];
