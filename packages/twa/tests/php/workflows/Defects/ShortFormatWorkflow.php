<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ShortFormatWorkflow
{
    #[WorkflowMethod]
    public function run(): string
    {
        return sprintf('%s %s', 'a');
    }
}
