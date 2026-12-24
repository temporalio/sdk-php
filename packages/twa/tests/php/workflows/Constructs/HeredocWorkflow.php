<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HeredocWorkflow
{
    #[WorkflowMethod('Heredoc')]
    public function run(string $name)
    {
        yield Workflow::timer(1);
        $user = ['name' => $name];

        return [<<<TEXT
            Hello $name,
              your\tname is {$user['name']}
            \$5 $user[name]

            "Bye" \\
            TEXT, <<<"RAW"
        {$name}
        RAW, <<<EMPTY
            EMPTY, <<<FLAT
one
  two $name
FLAT];
    }
}
