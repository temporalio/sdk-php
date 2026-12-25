<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SumOfTextsWorkflow
{
    private string $label = 'a';

    #[WorkflowMethod]
    public function run()
    {
        return array_sum([$this->label, 'b']);
    }
}
