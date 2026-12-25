<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Temporal;
use Temporal\Internal\Workflow\ActivityProxy;

final class Stubs
{
    public static function make(string $class): ActivityProxy
    {
        return Temporal::newActivity()->build($class);
    }
}
