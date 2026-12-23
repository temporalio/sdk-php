<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CaughtShortFormatWorkflow
{
    #[WorkflowMethod]
    public function run(): string
    {
        try {
            return sprintf('%s %d', 'a');
        } catch (\ArgumentCountError $error) {
            return $error->getMessage();
        }
    }
}
