<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EmptyPromisesWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $results = [];
        $values = [];
        foreach ($results as $promise) {
            $values[] = yield $promise;
        }
        yield Workflow::timer(1);

        return \count($values);
    }
}
