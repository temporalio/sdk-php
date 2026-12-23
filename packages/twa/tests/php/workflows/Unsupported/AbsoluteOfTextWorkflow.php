<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsoluteOfTextWorkflow
{
    private string $label = 'a';

    #[WorkflowMethod]
    public function run()
    {
        return abs($this->label);
    }
}
