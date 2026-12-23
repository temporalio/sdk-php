<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IteratorCallback
{
    #[WorkflowMethod]
    public function run()
    {
        return iterator_apply(new \ArrayIterator([1]), 'time');
    }
}
