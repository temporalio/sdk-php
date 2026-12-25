<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ListIdentityWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [[1] === ['1'], [1] === [1]];
    }
}
