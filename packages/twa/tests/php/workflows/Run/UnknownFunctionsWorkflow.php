<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownFunctionsWorkflow
{
    #[WorkflowMethod]
    public function run(string $text)
    {
        $first = str_rot13($text);
        $second = ucfirst(str_rot13('b'));

        return 'done';
    }
}
