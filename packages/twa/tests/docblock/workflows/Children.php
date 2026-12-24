<?php

declare(strict_types=1);

namespace Shop;

use Acme\Builder\Temporal;
use Temporal\Internal\Workflow\ChildWorkflowProxy;
use Temporal\Workflow;

final class Children
{
    /**
     * @template T of object
     * @param class-string<T> $class
     * @return ChildWorkflowProxy<T>
     */
    public static function awaited(string $class): ChildWorkflowProxy
    {
        Workflow::getLogger()->info('A child starts.');

        return Temporal::newChild()->withWorkflowId('child')->build($class);
    }
}
