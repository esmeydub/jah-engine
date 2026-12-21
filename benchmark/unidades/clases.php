<?php
interface Marked {}
class RootItem implements Marked {}
class MiddleItem extends RootItem {}
class ChildItem extends MiddleItem {}
function checkItems(&$total, $item) {
    for ($i = 0; $i < 3000; $i++) {
        if ($item instanceof Marked) { $total++; }
        if ($item instanceof RootItem) { $total++; }
        if ($item instanceof ArrayAccess) { $total++; }
    }
    yield $total;
}
$total = 0;
echo checkItems($total, new ChildItem())->current();
