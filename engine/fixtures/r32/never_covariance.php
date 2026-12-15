<?php
class A { static function stop(): void {} }
class B extends A { static function stop(): never { throw new Exception('end'); } }
try { B::stop(); } catch (Exception $e) { echo $e->getMessage(), "
"; }
