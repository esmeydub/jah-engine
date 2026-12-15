<?php
function pressure($iterations) {
    $completed = 0;
    while ($completed < $iterations) {
        $garbage = new stdClass;
        $garbage->self = $garbage;
        $completed = $completed + 1;
    }
    return $completed;
}

interface I {}
class Item implements I {
    public $n = 8;
    public $during = 0;
    public $same = false;
}
class A { static function keep($item): I { return $item; } }
class B extends A {
    static function keep($item): Item {
        $item->during = pressure(70000);
        return $item;
    }
}

function make_kept() {
    $item = new Item;
    $result = B::keep($item);
    $result->same = $result === $item;
    unset($item);
    return $result;
}

$result = make_kept();
$after = pressure(70000);
echo $result->n, "\n";
return [$result->during, $after, $result->same, $result->n];
