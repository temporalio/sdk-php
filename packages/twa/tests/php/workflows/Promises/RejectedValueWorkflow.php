<?php

declare(strict_types=1);

namespace App\Promises;

use Temporal\Internal\Promise\RejectedValue;
use Temporal\Promise;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RejectedValueWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Promise::reject('broken');
        } catch (RejectedValue $e) {
            return [$e->value, $e->getMessage()];
        }
    }
}
