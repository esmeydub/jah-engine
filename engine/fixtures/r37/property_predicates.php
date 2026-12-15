<?php
class Marker { public $yes = 7; private $hidden = 8; }
$marker = new Marker();
var_dump(property_exists($marker, 'yes'));
var_dump(property_exists('Marker', 'hidden'));
var_dump(property_exists(object_or_class: 'Marker', property: 'no'));
var_dump(property_exists('stdClass', 'yes'));
$plain = new stdClass();
$plain->dynamic = 4;
var_dump(property_exists($plain, 'dynamic'));
