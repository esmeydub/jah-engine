<?php
namespace One { const VALUE = 3; }
namespace One\Two { const VALUE = 4; }
namespace { echo One\VALUE, '|', One\Two\VALUE, "\n"; }
