<?php
try { define([], 1); } catch (TypeError $error) { echo $error->getMessage(), "\n"; }
try { defined([]); } catch (TypeError $error) { echo $error->getMessage(), "\n"; }
try { constant([]); } catch (TypeError $error) { echo $error->getMessage(), "\n"; }
