import unittest
from benchmark import gates


def sample(ms=11, duration=20, phases=(0, 1, 2)):
    return [dict(elapsed_s=str(duration * (i + 1) / 300), frame_ms=str(ms),
                 phase=str(phases[min(len(phases) - 1, i * len(phases) // 300)]))
            for i in range(300)]


class BudgetGateTests(unittest.TestCase):
    def test_requires_transition_phases(self):
        self.assertFalse(gates(sample(phases=(0,)), 20, True)['complete'])
        self.assertTrue(gates(sample(), 20, True)['headroom_pass'])

    def test_incomplete_run_fails(self):
        self.assertFalse(gates(sample(duration=19), 20)['headroom_pass'])

    def test_deadline_and_headroom_are_distinct(self):
        result = gates(sample(ms=14), 20)
        self.assertTrue(result['deadline_pass'])
        self.assertFalse(result['headroom_pass'])

    def test_slow_short_phase_cannot_hide_in_whole_run(self):
        rows = sample(phases=(0,))
        for row in rows[100:110]:
            row.update(phase='1', frame_ms='25')
        for row in rows[110:]:
            row['phase'] = '2'
        self.assertFalse(gates(rows, 20, True)['headroom_pass'])

    def test_nonfinite_intervals_fail(self):
        rows = sample()
        rows[0]['frame_ms'] = 'nan'
        self.assertFalse(gates(rows, 20)['complete'])


if __name__ == '__main__':
    unittest.main()
