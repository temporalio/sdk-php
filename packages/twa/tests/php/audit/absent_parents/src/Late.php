<?php

declare(strict_types=1);

namespace Example\Absent;

use Acme\LateProblem;

final class Late extends \RuntimeException implements LateProblem {}
