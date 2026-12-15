<?php
namespace One {
    class Item {}
}
namespace Two {
    class Item {}
    $a = new Item;
    $b = new \One\Item;
    $c = new \stdClass;
    echo get_class($a), '|', get_class($b), '|', get_class($c), "\n";
    var_dump($a instanceof Item, $b instanceof Item, $b instanceof \One\Item, $c instanceof \stdClass);
}
