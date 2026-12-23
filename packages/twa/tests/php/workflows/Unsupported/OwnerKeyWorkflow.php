<?php

declare(strict_types=1);

namespace App\Unsupported;

use App\Dto\Note;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OwnerKeyWorkflow
{
    /** @var list<Note> */
    private array $notes = [];

    #[WorkflowMethod]
    public function run()
    {
        $this->notes[] = new Note();
        $index = 0;
        $this->notes[$index + 0]->text = ($index = 'changed');

        return $index;
    }
}
