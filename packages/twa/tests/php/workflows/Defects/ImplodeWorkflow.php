<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ImplodeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [\implode(',', [5]), \implode(',', [null]), \implode(',', [true, false]), \implode(',', []), \implode('-', [1, 'a'])];
    }
}
