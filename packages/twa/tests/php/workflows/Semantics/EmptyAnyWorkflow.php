<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Promise;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EmptyAnyWorkflow
{
    #[WorkflowMethod('EmptyAny')]
    public function run()
    {
        try {
            yield Promise::any([]);
        } catch (\LengthException $e) {
            return 'empty';
        }

        return 'any';
    }
}
