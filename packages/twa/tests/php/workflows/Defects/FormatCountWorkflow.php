<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FormatCountWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            return \sprintf('%s %s', \bin2hex('a'));
        } catch (\ArgumentCountError $error) {
            return $error->getMessage();
        }
    }
}
