<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MemoWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        Workflow::upsertMemo(['step' => 1, 'old' => 'value']);
        yield Workflow::timer(1);
        $info = Workflow::getInfo();
        $first = $info->memo['step'];
        Workflow::upsertMemo(['step' => $first + 1, 'old' => null]);

        return [$first, $info->memo['step'], Workflow::getInfo()->memo['old'] ?? 'removed'];
    }
}
