<?php
class PrintTool{public static function render($x){return print_r($x,true);}}echo PrintTool::render(17);
