<?php
try { define('C::X', 1); } catch (ValueError $error) { echo $error->getMessage(), "\n"; }
