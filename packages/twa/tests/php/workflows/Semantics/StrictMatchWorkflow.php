<?php

declare(strict_types=1);

namespace App\Semantics;

use App\Branches\Shop;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StrictMatchWorkflow
{
    #[WorkflowMethod]
    public function run(mixed $value)
    {
        $answer = match (true) {
            $value => 'yes',
            default => 'no',
        };
        if ($answer === 'no') {
            yield Shop::activities()->ship();
        }
    }
}
