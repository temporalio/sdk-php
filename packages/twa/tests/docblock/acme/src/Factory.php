<?php

declare(strict_types=1);

namespace Acme\Builder;

use Temporal\Internal\Workflow\ActivityProxy;

final class Factory
{
    /**
     * @template T of object
     * @param class-string<T> $class
     * @return ActivityProxy<T>
     */
    public static function proxy(string $class): ActivityProxy
    {
        return ActivityBuilder::new()->build($class);
    }

    public static function untyped(string $class): ActivityProxy
    {
        return ActivityBuilder::new()->build($class);
    }
}
