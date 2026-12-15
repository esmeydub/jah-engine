<?php
namespace Model;
class Item {}
function create(): Item { return new Item; }
namespace Client;
use Model\Item as ResultItem;
function build(): ResultItem { return \Model\create(); }
echo get_class(build()), '|', get_debug_type(\Model\create()), '|', ResultItem::class, "\n";
