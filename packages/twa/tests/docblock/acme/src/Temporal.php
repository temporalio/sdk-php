<?php

declare(strict_types=1);

namespace Acme\Builder;

/**
 * @method static ActivityBuilder newActivity()
 * @method static ChildBuilder newChild()
 * @method static int count()
 */
final class Temporal
{
    public static function __callStatic(string $name, array $arguments): mixed
    {
        return ActivityBuilder::new();
    }
}
