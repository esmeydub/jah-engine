<?php
namespace Model {
    interface I {}
    class A implements I {}
}
namespace Consumer {
    use Model\I as Contract;
    use Model\A as Item;
    function keep(Contract $value): Contract { return $value; }
    echo get_class(keep(new Item())), "\n";
}
