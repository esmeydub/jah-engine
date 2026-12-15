<?php
namespace Example;
const KEY = 6;
define('KEY', 4);
echo KEY, '|', constant('KEY'), '|', constant('Example\KEY'), "\n";
