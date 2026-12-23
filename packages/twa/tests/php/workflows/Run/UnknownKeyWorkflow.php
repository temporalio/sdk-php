<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownKeyWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $sizes = [\bin2hex('a') => 1];
        $sizes[\bin2hex('b')] = 2;

        return $sizes;
    }
}
