<?php
namespace A { const ITEM = 8; }
namespace B { use const A\ITEM as X; echo X, "\n"; }
namespace B { const X = 9; echo X, "\n"; }
