<?php

declare(strict_types=1);

namespace Acme\Builder;

use Temporal\Internal\Workflow\ChildWorkflowProxy;

final class ChildBuilder
{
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
