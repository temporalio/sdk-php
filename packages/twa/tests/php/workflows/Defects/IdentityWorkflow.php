<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class IdentityWorkflow
{
    #[WorkflowMethod]
    public function run(bool $flag)
    {
        $draft = $flag ? new Draft() : 1;
        $other = $flag ? 2 : new Draft();
        $chosen = match (true) {
            $draft === 1 => 'one',
            default => 'other',
        };

        return [$draft === 1, $draft === $other, \in_array($draft, [1, 2], true), $chosen];
    }
}
