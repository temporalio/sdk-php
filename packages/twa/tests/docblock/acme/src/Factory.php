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

    /**
     * @template T of object
     * @param class-string<T>|null $class
     * @return ($class is class-string ? T&ActivityProxy<T> : ActivityStubInterface<T>)
     */
    public static function activity(?string $class = null, int $timeout = 5, int $cancellationType = 0): object
    {
        throw new \LogicException((string) $class);
    }

    public static function untyped(string $class): ActivityProxy
    {
        return ActivityBuilder::new()->build($class);
    }
}
