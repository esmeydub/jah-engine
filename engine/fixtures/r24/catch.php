<?php
namespace Test;
use DivisionByZeroError as Fault;
try { intdiv(1,0); }
catch (DivisionByZeroError $e) { echo 'wrong'; }
catch (Fault $e) { echo get_class($e), '|'; }
try { throw new \Exception('message'); }
catch (\Exception $e) { echo $e->getMessage(), "\n"; }
