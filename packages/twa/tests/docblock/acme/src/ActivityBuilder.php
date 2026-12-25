<?php

declare(strict_types=1);

namespace Acme\Builder;

use Temporal\Internal\Workflow\ActivityProxy;

/**
 * @method self withStartToCloseTimeout(int $seconds)
 * @method self withCancellationType(int $type)
 */
final class ActivityBuilder
{
    public static function new(): ActivityBuilder
    {
        return new self();
    }

    public function __call(string $name, array $arguments): self
    {
        return $this;
    }

    /**
     * @template T of object
     * @param class-string<T> $class
     * @return ActivityProxy<T>
     */
    public function build(string $class): ActivityProxy
    {
        throw new \LogicException($class);
    }
}
