<?php
define('has space', 13);
define('[[[', 14);
define('', 15);
echo constant('has space'), '|', constant('[[['), '|', constant(''), "\n";
