<?php

declare(strict_types=1);

namespace Acme\Builder;

use Temporal\Internal\Workflow\ChildWorkflowProxy;

/**
 * @method self withWorkflowId(string $id)
 */
final class ChildBuilder
{
    public function __call(string $name, array $arguments): self
    {
        return $this;
    }

    /**
     * @template T of object
     * @param class-string<T> $class
     * @return ChildWorkflowProxy<T>
     */
    public function build(string $class): ChildWorkflowProxy
    {
        throw new \LogicException($class);
    }
}
