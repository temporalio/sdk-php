<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplacedTextWorkflow
{
    #[WorkflowMethod]
    public function run(string $text)
    {
        $plain = preg_replace('~://[^/]*~', '://', $text);

        return 'done';
    }
}
